// A question whose topic could not be stored waits here for the field on Start.
class ReturnedQuestion {
  text = $state('')

  put(question: string) {
    this.text = [this.text, question].filter(Boolean).join('\n\n')
  }

  take(): string {
    const question = this.text
    this.text = ''
    return question
  }
}

export const returnedQuestion = new ReturnedQuestion()
